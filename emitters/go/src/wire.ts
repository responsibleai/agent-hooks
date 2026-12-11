// Copyright (c) Microsoft. All rights reserved.

// The template is Go source; String.raw keeps Go's escape sequences intact.
export const wireSupport = String.raw`// Optional distinguishes a missing member from a present value, including zero.
type Optional[T any] struct {
	value   T
	present bool
}

// Some constructs a present member.
func Some[T any](value T) Optional[T] {
	return Optional[T]{value: value, present: true}
}

// Get returns the value and whether the member was present.
func (o Optional[T]) Get() (T, bool) { return o.value, o.present }

// Nullable distinguishes null, a non-null value, and an unset Go zero value.
type Nullable[T any] struct {
	value T
	state uint8
}

// Null constructs an explicit JSON null.
func Null[T any]() Nullable[T] { return Nullable[T]{state: 1} }

// NonNull constructs a non-null value.
func NonNull[T any](value T) Nullable[T] {
	return Nullable[T]{value: value, state: 2}
}

// IsNull reports whether the value is explicitly null.
func (n Nullable[T]) IsNull() bool { return n.state == 1 }

// Get returns the value and whether it is non-null and set.
func (n Nullable[T]) Get() (T, bool) { return n.value, n.state == 2 }

// NullValue represents a field whose only allowed wire value is null.
type NullValue struct{}

// RawJSON is an opaque validated JSON token. Its zero value is unset.
// The contract codecs do not interpret members inside opaque JSON.
type RawJSON struct {
	token string
}

// ParseRawJSON validates and retains a JSON token without numeric conversion.
func ParseRawJSON(data []byte) (RawJSON, error) {
	var value RawJSON
	err := value.UnmarshalJSON(data)
	return value, err
}

// String returns the retained token, or an empty string if unset.
func (r RawJSON) String() string { return r.token }

func (r RawJSON) MarshalJSON() ([]byte, error) { return r.encodeJSON() }

func (r *RawJSON) UnmarshalJSON(data []byte) error { return unmarshal[RawJSON](data, r) }

func (r *RawJSON) decodeJSON(data []byte) error {
	r.token = string(data)
	return nil
}

func (r RawJSON) encodeJSON() ([]byte, error) {
	if r.token == "" {
		return nil, errUnset
	}
	return []byte(r.token), nil
}

// Integer retains an exact JSON number token with integral mathematical value.
// Its zero value is unset; use ParseInteger or IntegerFromInt64 to construct one.
type Integer struct {
	token string
}

// ParseInteger validates an integral JSON number without binary floating point.
func ParseInteger(token string) (Integer, error) {
	var value Integer
	err := value.UnmarshalJSON([]byte(token))
	return value, err
}

// IntegerFromInt64 constructs an Integer from an int64.
func IntegerFromInt64(value int64) Integer {
	return Integer{token: strconv.FormatInt(value, 10)}
}

// String returns the retained token, or an empty string if unset.
func (n Integer) String() string { return n.token }

func (n Integer) MarshalJSON() ([]byte, error) { return n.encodeJSON() }

func (n *Integer) UnmarshalJSON(data []byte) error { return unmarshal[Integer](data, n) }

func (n *Integer) decodeJSON(data []byte) error {
	if !numberToken(data) || !isIntegral(data) {
		return errKind
	}
	n.token = string(data)
	return nil
}

func (n Integer) encodeJSON() ([]byte, error) {
	if n.token == "" {
		return nil, errUnset
	}
	return []byte(n.token), nil
}

func numberToken(data []byte) bool {
	return len(data) != 0 && (data[0] == '-' || data[0] >= '0' && data[0] <= '9')
}

// data has already passed the native JSON syntax check. Count decimal places
// and trailing zero digits instead of constructing a decimal power.
func isIntegral(data []byte) bool {
	fractional, trailing := 0, 0
	dot, nonzero := false, false
	i := 0
	if data[0] == '-' {
		i++
	}
	for ; i < len(data) && data[i] != 'e' && data[i] != 'E'; i++ {
		c := data[i]
		if c == '.' {
			dot = true
			continue
		}
		if dot {
			fractional++
		}
		if c == '0' {
			trailing++
		} else {
			nonzero = true
			trailing = 0
		}
	}
	if !nonzero {
		return true
	}
	exponent, limit := 0, len(data)
	if i < len(data) {
		i++
		negative := data[i] == '-'
		if negative || data[i] == '+' {
			i++
		}
		for ; i < len(data); i++ {
			digit := int(data[i] - '0')
			if exponent > limit/10 || exponent == limit/10 && digit > limit%10 {
				exponent = limit
				break
			}
			exponent = exponent*10 + digit
		}
		if negative {
			exponent = -exponent
		}
	}
	return exponent >= fractional-trailing
}

var (
	errSyntax    = errors.New("draft: invalid JSON syntax or Unicode")
	errKind      = errors.New("draft: unexpected JSON kind or value")
	errUnset     = errors.New("draft: unset contract value")
	errDuplicate = errors.New("draft: duplicate object key")
	errUnknown   = errors.New("draft: unknown object key")
	errCollision = errors.New("draft: extra member collides with a known key")
	errTag       = errors.New("draft: missing or invalid union discriminator")
	errVariant   = errors.New("draft: missing or unsupported union variant")
)

type codec[T any] struct {
	decode func([]byte) (T, error)
	encode func(T) ([]byte, error)
}

type contractValue interface {
	encodeJSON() ([]byte, error)
}

type contractPointer[T any] interface {
	*T
	decodeJSON([]byte) error
}

func contract[T contractValue, P contractPointer[T]]() codec[T] {
	return codec[T]{
		decode: func(data []byte) (T, error) {
			var value T
			err := P(&value).decodeJSON(data)
			return value, err
		},
		encode: T.encodeJSON,
	}
}

func unmarshal[T any, P contractPointer[T]](data []byte, target P) error {
	if target == nil {
		return errUnset
	}
	if !json.Valid(data) || !validUnicode(data) {
		return errSyntax
	}
	return target.decodeJSON(bytes.Trim(data, " \t\r\n"))
}

func marshal(value contractValue) ([]byte, error) {
	data, err := value.encodeJSON()
	if err != nil {
		return nil, err
	}
	// Composing valid raw tokens may exceed the native JSON depth limit.
	if !json.Valid(data) {
		return nil, errSyntax
	}
	return data, nil
}

// encoding/json may replace invalid UTF-8 or unpaired surrogate escapes.
// Check once at entry before typed objects decode their already-checked slices.
func validUnicode(data []byte) bool {
	for i := 0; i < len(data); {
		c := data[i]
		i++
		if c >= utf8.RuneSelf {
			_, size := utf8.DecodeRune(data[i-1:])
			if size == 1 {
				return false
			}
			i += size - 1
		} else if c == '\\' {
			if data[i] == 'u' {
				code := hexUnit(data[i+1 : i+5])
				i += 5
				switch {
				case code >= 0xD800 && code <= 0xDBFF:
					if i+6 > len(data) || data[i] != '\\' || data[i+1] != 'u' {
						return false
					}
					low := hexUnit(data[i+2 : i+6])
					if low < 0xDC00 || low > 0xDFFF {
						return false
					}
					i += 6
				case code >= 0xDC00 && code <= 0xDFFF:
					return false
				}
			} else {
				i++
			}
		}
	}
	return true
}

// Only called with four digits from a syntactically valid JSON escape.
func hexUnit(digits []byte) uint16 {
	var result uint16
	for _, c := range digits {
		result <<= 4
		switch {
		case c >= 'a':
			result |= uint16(c-'a') + 10
		case c >= 'A':
			result |= uint16(c-'A') + 10
		default:
			result |= uint16(c - '0')
		}
	}
	return result
}

func stringCodec() codec[string] {
	return codec[string]{
		decode: func(data []byte) (string, error) {
			var value string
			if len(data) == 0 || data[0] != '"' || json.Unmarshal(data, &value) != nil {
				return "", errKind
			}
			return value, nil
		},
		encode: func(value string) ([]byte, error) {
			if !utf8.ValidString(value) {
				return nil, errSyntax
			}
			return json.Marshal(value)
		},
	}
}

func boolCodec() codec[bool] {
	return codec[bool]{
		decode: func(data []byte) (bool, error) {
			switch string(data) {
			case "true":
				return true, nil
			case "false":
				return false, nil
			default:
				return false, errKind
			}
		},
		encode: func(value bool) ([]byte, error) { return strconv.AppendBool(nil, value), nil },
	}
}

func nullCodec() codec[NullValue] {
	return codec[NullValue]{
		decode: func(data []byte) (NullValue, error) {
			if string(data) != "null" {
				return NullValue{}, errKind
			}
			return NullValue{}, nil
		},
		encode: func(NullValue) ([]byte, error) { return []byte("null"), nil },
	}
}

func floatCodec() codec[float64] {
	return codec[float64]{
		decode: func(data []byte) (float64, error) {
			var value float64
			if !numberToken(data) || json.Unmarshal(data, &value) != nil {
				return 0, errKind
			}
			if value == 0 {
				for _, c := range data {
					if c == 'e' || c == 'E' {
						break
					}
					if c >= '1' && c <= '9' {
						return 0, errKind // Nonzero mantissa underflowed to zero.
					}
				}
			}
			return value, nil
		},
		encode: func(value float64) ([]byte, error) {
			if math.IsNaN(value) || math.IsInf(value, 0) {
				return nil, errKind
			}
			return json.Marshal(value)
		},
	}
}

func literalCodec[T comparable](base codec[T], literal T) codec[T] {
	return codec[T]{
		decode: func(data []byte) (T, error) {
			value, err := base.decode(data)
			if err != nil || value != literal {
				return value, errKind
			}
			return value, nil
		},
		encode: func(value T) ([]byte, error) {
			if value != literal {
				return nil, errKind
			}
			return base.encode(value)
		},
	}
}

func nullableCodec[T any](inner codec[T]) codec[Nullable[T]] {
	return codec[Nullable[T]]{
		decode: func(data []byte) (Nullable[T], error) {
			if string(data) == "null" {
				return Null[T](), nil
			}
			value, err := inner.decode(data)
			return NonNull(value), err
		},
		encode: func(value Nullable[T]) ([]byte, error) {
			if value.IsNull() {
				return []byte("null"), nil
			}
			if x, ok := value.Get(); ok {
				data, err := inner.encode(x)
				if err != nil {
					return nil, err
				}
				if string(data) == "null" {
					return nil, errKind
				}
				return data, nil
			}
			return nil, errUnset
		},
	}
}

func arrayCodec[T any](item codec[T]) codec[[]T] {
	return codec[[]T]{
		decode: func(data []byte) ([]T, error) {
			var tokens []json.RawMessage
			if len(data) == 0 || data[0] != '[' || json.Unmarshal(data, &tokens) != nil {
				return nil, errKind
			}
			values := make([]T, len(tokens))
			for i, token := range tokens {
				value, err := item.decode(token)
				if err != nil {
					return nil, err
				}
				values[i] = value
			}
			return values, nil
		},
		encode: func(values []T) ([]byte, error) {
			if values == nil {
				return nil, errUnset
			}
			data := []byte{'['}
			for i, value := range values {
				token, err := item.encode(value)
				if err != nil {
					return nil, err
				}
				if i != 0 {
					data = append(data, ',')
				}
				data = append(data, token...)
			}
			return append(data, ']'), nil
		},
	}
}

func recordCodec[T any](item codec[T]) codec[map[string]T] {
	return codec[map[string]T]{
		decode: func(data []byte) (map[string]T, error) {
			fields, err := readObject(data)
			if err != nil {
				return nil, err
			}
			if len(fields) == 0 {
				return make(map[string]T), nil
			}
			return decodeExtras(fields, item)
		},
		encode: func(values map[string]T) ([]byte, error) {
			if values == nil {
				return nil, errUnset
			}
			var out objectWriter
			if err := writeExtras(&out, values, item, nil); err != nil {
				return nil, err
			}
			return out.finish(), nil
		},
	}
}

type members map[string]json.RawMessage

func readObject(data []byte) (members, error) {
	if len(data) == 0 || data[0] != '{' {
		return nil, errKind
	}
	decoder := json.NewDecoder(bytes.NewReader(data))
	if _, err := decoder.Token(); err != nil {
		return nil, errSyntax
	}
	result := make(members)
	for decoder.More() {
		token, err := decoder.Token()
		if err != nil {
			return nil, errSyntax
		}
		key, ok := token.(string)
		if !ok {
			return nil, errSyntax
		}
		if _, exists := result[key]; exists {
			return nil, errDuplicate
		}
		var raw json.RawMessage
		if err := decoder.Decode(&raw); err != nil {
			return nil, errSyntax
		}
		result[key] = raw
	}
	if _, err := decoder.Token(); err != nil {
		return nil, errSyntax
	}
	return result, nil
}

func readMember[T any](fields members, key string, out *T, c codec[T]) error {
	data, ok := fields[key]
	if !ok {
		return fmt.Errorf("draft: missing required member %q", key)
	}
	delete(fields, key)
	value, err := c.decode(data)
	if err != nil {
		return fmt.Errorf("draft: member %q: %w", key, err)
	}
	*out = value
	return nil
}

func readOptional[T any](fields members, key string, out *Optional[T], c codec[T]) error {
	if _, ok := fields[key]; !ok {
		return nil
	}
	var value T
	if err := readMember(fields, key, &value, c); err != nil {
		return err
	}
	*out = Some(value)
	return nil
}

func readFixed[T comparable](fields members, key string, c codec[T]) error {
	var value T
	return readMember(fields, key, &value, c)
}

func decodeExtras[T any](fields members, c codec[T]) (map[string]T, error) {
	if len(fields) == 0 {
		return nil, nil
	}
	values := make(map[string]T, len(fields))
	for key, data := range fields {
		value, err := c.decode(data)
		if err != nil {
			return nil, err
		}
		values[key] = value
	}
	return values, nil
}

type objectWriter struct{ bytes.Buffer }

func (w *objectWriter) member(key string, data []byte) error {
	name, err := stringCodec().encode(key)
	if err != nil {
		return err
	}
	if w.Len() == 0 {
		w.WriteByte('{')
	} else {
		w.WriteByte(',')
	}
	w.Write(name)
	w.WriteByte(':')
	w.Write(data)
	return nil
}

func (w *objectWriter) finish() []byte {
	if w.Len() == 0 {
		return []byte("{}")
	}
	w.WriteByte('}')
	return w.Bytes()
}

func writeMember[T any](w *objectWriter, key string, value T, c codec[T]) error {
	data, err := c.encode(value)
	if err != nil {
		return fmt.Errorf("draft: member %q: %w", key, err)
	}
	return w.member(key, data)
}

func writeOptional[T any](w *objectWriter, key string, value Optional[T], c codec[T]) error {
	if v, ok := value.Get(); ok {
		return writeMember(w, key, v, c)
	}
	return nil
}

func writeExtras[T any](w *objectWriter, values map[string]T, c codec[T], known func(string) bool) error {
	keys := make([]string, 0, len(values))
	for key := range values {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		if known != nil && known(key) {
			return errCollision
		}
		data, err := c.encode(values[key])
		if err != nil {
			return err
		}
		if err := w.member(key, data); err != nil {
			return err
		}
	}
	return nil
}

type wireTag struct {
	kind  byte
	value string
}

func readTag(fields members, name string) (wireTag, error) {
	data, ok := fields[name]
	if !ok {
		return wireTag{}, nil
	}
	if len(data) != 0 && data[0] == '"' {
		value, err := stringCodec().decode(data)
		if err != nil {
			return wireTag{}, errTag
		}
		return wireTag{kind: 's', value: value}, nil
	}
	switch string(data) {
	case "true", "false":
		return wireTag{kind: 'b', value: string(data)}, nil
	default:
		return wireTag{}, errTag
	}
}`;

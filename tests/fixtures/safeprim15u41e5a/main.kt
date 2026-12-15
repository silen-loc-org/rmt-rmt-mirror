// A safe call on a boxed primitive receiver (row 15u41e5a): `toString`, `plus`, `toLong`, `code` on `Int?`, `Long?`,
// `Char?`, and a local `Int?`. kotlinc unboxes the temporary after its null test (`intValue`), so the primitive
// `String.valueOf(I)` gets an `int`, not the wrapper.
fun v(n: Int?): String = n?.toString() ?: "no"
fun w(n: Int?): Int? = n?.plus(1)
fun x(n: Long?): Long? = n?.toLong()
fun y(c: Char?): Int? = c?.code
fun q(n: Int?): String? = n?.toString()
fun loc(a: Int?): String {
    val n: Int? = a
    return n?.toString() ?: "no"
}
fun main() {
    println(v(1)); println(v(null))
    println(w(2)); println(w(null))
    println(x(3L)); println(x(null))
    println(y('a')); println(y(null))
    println(q(4)); println(q(null))
    println(loc(5)); println(loc(null))
}

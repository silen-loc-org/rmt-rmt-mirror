// A safe call on a boxed primitive receiver (row 15u41e5a): `toString`, `plus`, `toLong`, `code`, `Double`, `Char`,
// `Boolean` and `Long` receivers, as a function result, a local `Int?`, and a nullable result with no elvis.
fun v(n: Int?): String = n?.toString() ?: "no"
fun w(n: Int?): Int? = n?.plus(1)
fun x(n: Long?): Long? = n?.toLong()
fun y(c: Char?): Int? = c?.code
fun q(n: Int?): String? = n?.toString()
fun loc(a: Int?): String {
    val n: Int? = a
    return n?.toString() ?: "no"
}
fun z(d: Double?): String? = d?.toString()
fun ch(c: Char?): String = c?.toString() ?: "none"
fun bo(b: Boolean?): String = b?.toString() ?: "none"
fun lg(n: Long?): String? = n?.toString()

fun main() {
    println(v(1)); println(v(null))
    println(w(2)); println(w(null))
    println(x(3L)); println(x(null))
    println(y('a')); println(y(null))
    println(q(4)); println(q(null))
    println(loc(5)); println(loc(null))
    println(z(1.5)); println(z(null))
    println(ch('x')); println(ch(null))
    println(bo(true)); println(bo(null))
    println(lg(7L)); println(lg(null))
}

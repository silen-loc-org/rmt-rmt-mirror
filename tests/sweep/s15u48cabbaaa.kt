// Overloads that mix vararg and non-vararg candidates: the more specific parameter type wins
// before the non-vararg tie-break (row 15u48cabbaaa).
fun tag(x: Any?): String = "one:$x"
fun tag(vararg xs: String): String = "many:${xs.size}"

fun pick(x: String): String = "str:$x"
fun pick(vararg xs: Any?): String = "any:${xs.size}"

fun both(vararg xs: Any?): String = "va:${xs.size}"
fun both(x: Any?): String = "one:$x"

fun num(x: Number): String = "num:$x"
fun num(vararg xs: Int): String = "ints:${xs.size}"

fun cs(x: CharSequence): String = "cs:$x"
fun cs(vararg xs: String): String = "strs:${xs.size}"

fun mix(a: Any?, vararg rest: String): String = "a:${rest.size}"
fun mix(a: String, b: String): String = "ab:$a$b"

fun wide(vararg xs: Any): String = "wide:${xs.size}"
fun wide(vararg xs: String): String = "narrow:${xs.size}"

fun main() {
    println(tag("solo"))
    println(tag("a", "b"))
    println(tag(1))
    println(tag())
    println(tag(*arrayOf("s", "t")))
    println(pick("x"))
    println(pick(1))
    println(pick("x", "y"))
    println(both("z"))
    println(both(1, 2))
    println(num(3))
    println(num(1, 2, 3))
    println(cs("q"))
    println(cs("q", "r"))
    println(mix("p", "q"))
    println(mix("p"))
    println(mix("p", "q", "r"))
    println(wide("w"))
    println(wide("w", "v"))
    println(wide(1, "v"))
}

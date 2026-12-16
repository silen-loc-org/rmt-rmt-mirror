fun tag(x: Any?): String = "one:$x"
fun tag(vararg xs: String): String = "many:${xs.size}"

fun pick(x: String): String = "str:$x"
fun pick(vararg xs: Any?): String = "any:${xs.size}"

fun both(vararg xs: Any?): String = "va:${xs.size}"
fun both(x: Any?): String = "one:$x"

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
}

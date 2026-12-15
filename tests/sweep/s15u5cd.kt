// Row 15u5c: an object-typed value (`Any`, nullable `Int`, an array, a nullable `String`) in a template.
fun main() {
    val a: Any = "any"
    val n: Int? = null
    val arr = intArrayOf(1)
    val str: String? = null
    println("x $a y")
    println("x $n y")
    println("x $arr".substringBefore('@'))
    println("$a")
    println("$str")
    println("x ${arr.size} y")
}

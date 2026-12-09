fun f(s: Any): Int? = s as? Int

fun main() {
    val s: Any = "str"
    println(f(s))
    println(f(5))
}

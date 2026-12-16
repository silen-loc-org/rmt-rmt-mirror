fun <T> g(vararg x: T): Int = x.size
fun h(vararg x: Any): Int = x.size
fun k(vararg x: CharSequence): Int = x.size
fun <T : String> m(vararg x: T): Int = x.size
fun n(vararg x: Any?): Int = x.size
fun main() {
    val words = arrayOf("x", "y")
    println(g(*words))
    println(h(*words))
    println(k(*words))
    println(m(*words))
    println(n(*words))
    println(listOf(*words).size)
    println(listOf(*arrayOf<Any>("a")).size)
}

val lazyAny: Any? by lazy { 5 }

fun main() {
    val c by lazy { 7 }
    println(c)
    println(lazyAny)
}

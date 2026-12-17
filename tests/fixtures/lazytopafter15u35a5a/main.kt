fun main() {
    val c by lazy { 7 }
    val d by lazy { 8 }
    println(c)
    println(d)
}

val lazyAny: Any? by lazy { 5 }

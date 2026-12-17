// top-level `by lazy` lambdas among the local delegate getters and the local `lazy` lambdas (row 15u35a5a).
val lazyAny: Any? by lazy { 5 }

fun main() {
    val c by lazy { 7 }
    val d by lazy { 8 }
    println(c)
    println(d)
    println(lazyAny)
    println(topName)
}

fun other() {
    val e by lazy { "e" }
    println(e)
}

val topName: String by lazy { "top" }

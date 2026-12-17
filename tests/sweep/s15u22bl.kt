fun a(): Boolean {
    val d = runCatching { error("no") }
    return d.isFailure
}

fun b(): Boolean {
    val d = runCatching { throw IllegalStateException("b") }
    return d.isFailure
}

fun c(): Boolean {
    val d = runCatching { error("no"); 5 }
    return d.isFailure
}

fun i(): String? = runCatching { error("boom") }.exceptionOrNull()?.message

fun main() {
    println(a())
    println(b())
    println(c())
    println(i())
}

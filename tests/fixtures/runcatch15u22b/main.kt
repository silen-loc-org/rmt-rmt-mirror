fun a() {
    val d = runCatching { error("no") }
    println(d.isFailure)
}

fun b() {
    val d = runCatching { throw IllegalStateException() }
    println(d.isFailure)
}

fun c() {
    val d = runCatching { error("no"); 5 }
    println(d.isFailure)
}

fun f() {
    1.let { error("x") }
}

fun g() {
    run { error("no") }
}

fun i(): String? = runCatching { error("boom") }.exceptionOrNull()?.message

fun main() {
    a()
    b()
    c()
    f()
    g()
    println(i())
}

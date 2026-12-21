// Shapes of `r.also { }` and `r.apply { }` of a non-null `Result` (row 15u39c1a1a): run-correct, bytes differ
// (child rows 15u39c1a1a1 and 15u39c1a1a2). `this` of `apply`, the value read as a member call, in a list, a local,
// a template, an `Any`, a return and an `if`.
fun applyThis(r: Result<String>) {
    println(r.apply { println(this.getOrNull()) })
    println(r.apply { println(this.isSuccess) }.isFailure)
}
fun retAlso(r: Result<String>): Result<String> = r.also { println(it.isSuccess) }
fun retIf(c: Boolean, r: Result<String>): Result<String> = if (c) r.also { } else r
fun memberCall(r: Result<String>) {
    println(r.also { }.isSuccess)
    println(r.also { }.getOrElse { "d" })
    println(r.also { }.exceptionOrNull())
}
fun inList(r: Result<String>) {
    val xs = listOf(r.also { })
    println(xs.size)
    println(xs.first().getOrNull())
    println(xs)
}
fun local(r: Result<String>) {
    val ok = r
    val x = ok.also { println("in") }
    println(x)
    println("$x")
    println(x.getOrNull())
}
fun statement(r: Result<String>) {
    r.also { }
    r.apply { }
    println("done")
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    applyThis(ok)
    applyThis(bad)
    println(retAlso(ok))
    println(retAlso(bad))
    println(retIf(true, ok))
    println(retIf(false, bad))
    memberCall(ok)
    memberCall(bad)
    inList(ok)
    inList(bad)
    local(ok)
    local(bad)
    statement(ok)
    statement(bad)
}

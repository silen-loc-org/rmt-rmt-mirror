// A non-null `kotlin.Result` returned from functions that do not return `Result`: an expression body, a `return`, an `if`
// and a `when` branch, a nullable `Result` return (row 15u39c2).
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun retAny(r: Result<String>): Any = r
fun retAnyN(r: Result<String>): Any? = r
fun retBlock(r: Result<String>): Any {
    if (r.isFailure) return "failed"
    return r
}
fun retIf(r: Result<String>, c: Boolean): Any {
    if (c) return r
    return 1
}
fun retWhen(r: Result<String>, k: Int): Any = when (k) {
    0 -> r
    else -> k
}
fun retNullable(r: Result<String>): Result<String>? = r
fun retInline(r: Result<String>, c: Boolean): Any = if (c) r else "other"
fun show(a: Any?) {
    println("show=$a")
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    println(retAny(r))
    println(retAny(f))
    println(retAnyN(r))
    println(retBlock(f))
    println(retBlock(r))
    println(retIf(r, true))
    println(retIf(f, true))
    println(retIf(r, false))
    println(retWhen(r, 0))
    println(retWhen(f, 0))
    println(retWhen(r, 3))
    println("v=${retAny(r)} w=${retAny(f)}")
    show(retAny(r))
    show(retInline(f, true))
}

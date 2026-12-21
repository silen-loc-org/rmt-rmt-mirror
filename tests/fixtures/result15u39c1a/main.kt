fun wrap(r: Result<String>): Result<String>? = r
fun <T> firstOk(xs: List<Result<T>>): Result<T>? = xs.firstOrNull()
fun wrapGet(r: Result<String>) {
    println(wrap(r)?.getOrNull())
}
fun wrapCheck(r: Result<String>) {
    val w = wrap(r)
    if (w != null) println(w.isSuccess)
}
fun wrapFailure(r: Result<String>) {
    println(wrap(r)?.exceptionOrNull())
}
fun firstGet(ok: Result<String>) {
    println(firstOk(listOf(ok))?.getOrNull())
}
fun main() {
    val r = Result.success("x")
    wrapGet(r)
    wrapCheck(r)
    wrapFailure(r)
    firstGet(r)
}

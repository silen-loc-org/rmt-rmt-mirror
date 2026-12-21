// A `Result` member read through the lambda parameter of an inline call on a boxed receiver (child row 15u39c1a1):
// `n?.let { it.getOrNull() }`, `n?.let { it.isSuccess }` of a `Result<String>?` local, and `r.let { it.getOrNull() }`
// of a `Result`. The lambda's `it` aliases the box slot and the member reads the box as its value (wrong bytes at
// run time, `ClassCastException` or `true` for a failure); kotlinc prints the value.
fun letGet(r: Result<String>) {
    val n: Result<String>? = r
    println(n?.let { it.getOrNull() })
}
fun letSuccess(r: Result<String>) {
    val n: Result<String>? = r
    println(n?.let { it.isSuccess })
}
fun plainLet(r: Result<String>) {
    println(r.let { it.getOrNull() })
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    letGet(ok)
    letGet(bad)
    letSuccess(ok)
    letSuccess(bad)
    plainLet(ok)
    plainLet(bad)
}

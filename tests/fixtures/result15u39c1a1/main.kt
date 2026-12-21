fun letNull(r: Result<String>?) {
    println(r?.let { it.getOrNull() })
}
fun letNonNull(r: Result<String>) {
    println(r.let { it.getOrNull() })
}
fun letSuccess(r: Result<String>?) {
    println(r?.let { it.isSuccess })
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    letNull(ok)
    letNull(bad)
    letNull(null)
    letNonNull(ok)
    letNonNull(bad)
    letSuccess(ok)
    letSuccess(bad)
}

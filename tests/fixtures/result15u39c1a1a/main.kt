fun alsoOk(r: Result<String>) {
    println(r.also { println(it.getOrNull()) })
}
fun alsoEmpty(r: Result<String>) {
    println(r.also { })
}
fun applyEmpty(r: Result<String>) {
    println(r.apply { })
}
fun statement(r: Result<String>) {
    r.also { println("s") }
    r.apply { }
    println("done")
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    alsoOk(ok)
    alsoOk(bad)
    alsoEmpty(ok)
    alsoEmpty(bad)
    applyEmpty(ok)
    applyEmpty(bad)
    statement(ok)
    statement(bad)
}

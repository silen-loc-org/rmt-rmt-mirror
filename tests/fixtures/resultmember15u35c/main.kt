fun f(): Int = if (true) throw IllegalStateException("x") else 1
fun main() {
    val e = runCatching { f() }.exceptionOrNull()
    println(e?.message)
    val r = runCatching { 5 }
    println(r.isSuccess)
    println(r.exceptionOrNull())
}

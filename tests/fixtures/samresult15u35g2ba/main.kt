fun interface R {
    fun handle(x: Int): Result<String>
}

fun interface RG<T> {
    fun handle(x: T): Result<String>
}

fun use(h: R): String {
    val r = h.handle(1)
    println(r.getOrNull())
    println(r.exceptionOrNull()?.message)
    return "done"
}

fun main() {
    val h = R { x -> Result.success("v$x") }
    println(h.handle(3))
    println(use(R { x -> if (x > 0) Result.success("a$x") else Result.failure(IllegalStateException("b")) }))
    val tag = "t"
    println(use(R { x -> Result.failure(IllegalStateException("neg $x $tag")) }))
    val g = RG<Int> { x -> Result.success("g$x") }
    println(g.handle(4).getOrNull())
}

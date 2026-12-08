class B {
    fun m(): B = this
    fun n(): Int = 1
}

fun a(s: B, m: (B) -> B) = s.m().let(m)

fun b(s: B, m: (B) -> B) = s.m()
    .let(m)

fun c(s: B, m: (B) -> B) = s
    .m()
    .let(m)
    .n()

fun d(s: B, m: (B) -> B) = B().apply {
    println("x")
}.m()
    .let(m)
    .n()

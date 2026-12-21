@JvmInline
value class UserId(val raw: Int) {
    init {
        require(raw > 0) { "id must be positive: $raw" }
    }
}

@JvmInline
value class Trace(val raw: Int) {
    init {
        println("made $raw")
    }

    init {
        val doubled = raw * 2
        if (doubled > 10) println("big $doubled")
    }
}

@JvmInline
value class Span(val raw: Int) {
    val twice: Int
        get() = raw * 2

    init {
        require(raw >= 0)
    }
}

@JvmInline
value class Tag(val s: String) {
    init {
        require(s.isNotEmpty()) { "empty" }
    }
}

@JvmInline
value class Stamp(val t: Long) {
    init {
        check(t > 0L) { "stamp $t" }
    }
}

fun main() {
    println(UserId(3).raw)
    println(runCatching { UserId(0) }.exceptionOrNull()?.message)
    println(Trace(4).raw)
    println(Span(4).twice)
    println(runCatching { Span(-1) }.exceptionOrNull()?.message)
    println(Tag("a").s)
    println(runCatching { Tag("") }.exceptionOrNull()?.message)
    println(Stamp(5L).t)
    println(runCatching { Stamp(0L) }.exceptionOrNull()?.message)
}

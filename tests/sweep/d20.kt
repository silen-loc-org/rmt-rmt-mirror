// `object` expressions implementing generic interfaces, with captured locals and state.
interface Transformer<in A, out B> {
    fun apply(a: A): B
}

interface Named {
    val name: String
}

@JvmInline
value class Code(val raw: Int)

fun <A, M, B> compose(first: Transformer<A, M>, second: Transformer<M, B>): Transformer<A, B> = object : Transformer<A, B> {
    override fun apply(a: A): B {
        val mid = first.apply(a)
        return second.apply(mid)
    }
}

fun <T> constant(value: T): Transformer<Any?, T> = object : Transformer<Any?, T> {
    override fun apply(a: Any?): T = value
}

fun makeCounter(start: Int): Transformer<String, Int> {
    var calls = start
    return object : Transformer<String, Int>, Named {
        override val name: String = "counter"
        override fun apply(a: String): Int {
            calls += a.length
            return calls
        }
    }
}

fun main() {
    val lengths = object : Transformer<String, Int> {
        override fun apply(a: String): Int = a.length
    }
    println(lengths.apply("hello"))
    val codes = object : Transformer<Int, Code> {
        override fun apply(a: Int): Code = Code(a * 10)
    }
    println(codes.apply(4))
    println(listOf(1, 2).map { codes.apply(it) })
    val hex = object : Transformer<Code, String> {
        override fun apply(a: Code): String = Integer.toHexString(a.raw)
    }
    println(hex.apply(Code(255)))
    val chained = compose(codes, hex)
    println(chained.apply(3))
    val nullable = object : Transformer<String?, String> {
        override fun apply(a: String?): String = a ?: "none"
    }
    println(nullable.apply(null))
    println(nullable.apply("set"))
    println(constant(Code(7)).apply("ignored"))
    println(constant(listOf('a')).apply(null))
    println(constant(2.5).apply(Unit))

    val counter = makeCounter(100)
    println(counter.apply("ab"))
    println(counter.apply("cde"))
    println((counter as Named).name)

    val named = object : Named {
        override val name: String = "anon"
        val extra: Int = name.length * 2
    }
    println(named.name)
    println(named.extra)

    val longs: Transformer<Long, Long> = object : Transformer<Long, Long> {
        override fun apply(a: Long): Long = a * a
    }
    println(longs.apply(3_000_000_000L))
    val flags: Transformer<Boolean, String> = object : Transformer<Boolean, String> {
        override fun apply(a: Boolean): String = if (a) "yes" else "no"
    }
    println(listOf(true, false).map { flags.apply(it) })
    val chars = object : Transformer<Char, Int> {
        override fun apply(a: Char): Int = a.code - 'a'.code
    }
    println(chars.apply('d'))
    val pairs = object : Transformer<Pair<Int, Int>, Int> {
        override fun apply(a: Pair<Int, Int>): Int = a.first * a.second
    }
    println(pairs.apply(6 to 7))
    val sinks = mutableListOf<Any>()
    val recorder = object : Transformer<Any, Unit> {
        override fun apply(a: Any) {
            sinks.add(a)
        }
    }
    recorder.apply(Code(1))
    recorder.apply("two")
    recorder.apply(3.0)
    println(sinks)
}

// Generic interfaces with in and out variance, implemented and composed into pipelines.
interface Mapper<in A, out B> {
    fun map(a: A): B
}

interface Validator<in T> {
    fun check(t: T): String?
}

@JvmInline
value class Raw(val text: String)

@JvmInline
value class Count(val n: Int)

class Parse : Mapper<Raw, Count> {
    override fun map(a: Raw): Count = Count(a.text.length)
}

class Double2 : Mapper<Count, Count> {
    override fun map(a: Count): Count = Count(a.n * 2)
}

class ToText<T> : Mapper<T, String> {
    override fun map(a: T): String = "<$a>"
}

class NonEmpty : Validator<Raw> {
    override fun check(t: Raw): String? = if (t.text.isEmpty()) "empty" else null
}

class MaxLen(private val limit: Int) : Validator<CharSequence> {
    override fun check(t: CharSequence): String? = if (t.length > limit) "too long: ${t.length}" else null
}

fun <A, B, C> chain(first: Mapper<A, B>, second: Mapper<B, C>): Mapper<A, C> = object : Mapper<A, C> {
    override fun map(a: A): C = second.map(first.map(a))
}

fun <A, B> mapAll(xs: List<A>, m: Mapper<A, B>): List<B> = xs.map { m.map(it) }

fun <T> validateAll(xs: List<T>, v: Validator<T>): List<String> = xs.mapNotNull { v.check(it) }

fun main() {
    val parse = Parse()
    println(parse.map(Raw("hello")))
    println(Double2().map(Count(21)))
    val both = chain(parse, Double2())
    println(both.map(Raw("abc")))
    val toText: Mapper<Count, String> = ToText()
    println(chain(both, toText).map(Raw("four")))
    println(mapAll(listOf(Raw("a"), Raw("bb")), parse))
    println(mapAll(listOf(Count(1), Count(2)), Double2()))
    println(mapAll(listOf(1, 2), ToText<Int>()))
    println(mapAll(listOf('x'), ToText<Char>()))
    println(mapAll(listOf(Count(5)), ToText<Any>()))

    val asAny: Mapper<Any, Any> = ToText<Any>()
    println(asAny.map(Raw("any")))
    println(asAny.map(42))
    val fromCount: Mapper<Count, Any> = object : Mapper<Count, Any> {
        override fun map(a: Count): Any = if (a.n > 2) a else a.n.toString()
    }
    println(mapAll(listOf(Count(1), Count(3)), fromCount))

    val nonEmpty = NonEmpty()
    println(validateAll(listOf(Raw(""), Raw("ok"), Raw("")), nonEmpty))
    val limit: Validator<CharSequence> = MaxLen(3)
    println(validateAll(listOf("ab", "abcd", "xyzzy"), limit))
    println(validateAll(listOf(StringBuilder("sb"), StringBuilder("sbbbb")), limit))
    val strictNames: Validator<String> = MaxLen(4)
    println(validateAll(listOf("ann", "bartholomew"), strictNames))
    println(strictNames.check("abcde"))

    val nullableMapper = object : Mapper<String?, Int> {
        override fun map(a: String?): Int = a?.length ?: -1
    }
    println(mapAll(listOf<String?>(null, "four"), nullableMapper))
    println(chain(nullableMapper, ToText<Int>()).map("abc"))
    val boolMapper: Mapper<Boolean, Char> = object : Mapper<Boolean, Char> {
        override fun map(a: Boolean): Char = if (a) 'T' else 'F'
    }
    println(mapAll(listOf(true, false, true), boolMapper))
    println(chain(boolMapper, ToText<Char>()).map(false))
    val longMapper = object : Mapper<Long, Long> {
        override fun map(a: Long): Long = a / 3
    }
    println(mapAll(listOf(10L, -10L), longMapper))
    println(chain(longMapper, ToText<Long>()).map(9L))
}

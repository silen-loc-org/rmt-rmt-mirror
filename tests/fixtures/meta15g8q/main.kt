fun interface Loader {
    fun load(name: String): String?
}

interface Range<T> {
    fun matches(t: T): Boolean
}

data object Wild : Range<Any?> {
    override fun matches(t: Any?): Boolean = true
}

open class BaseMeta(val label: String)
class EnumMeta<T : Enum<T>>(val tag: String) : BaseMeta(tag)

open class GenericBase<A, B>(val a: A, val b: B)
class SubMeta(x: String) : GenericBase<String, Int>(x, 1)

data class PrivData(private val secret: String, val shown: Int)

@JvmInline
value class Code(val value: String)

interface Builder<IN : Any, OUT> {
    fun opt(name: String): Pair<IN, OUT?>
    fun pairs(): List<Pair<String, String>>
}

fun <T : Any> nonNull(x: T?): T? = x

fun main() {
    val d = PrivData("s", 1)
    println(d.shown)
    if (Wild.matches(null)) println("yes")
    println(Code("ok").value)
    println(SubMeta("a").a)
    println(nonNull("hi"))
}

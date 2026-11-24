import kotlin.random.Random

const val TOP_CONST = "top"

interface Proto {
    fun run(
        x: String,
        y: String? = null
    ): String

    fun close() {
        println(TOP_CONST)
    }

    companion object {
        const val VERSION = "1.1"
        internal const val LABEL = "lbl"
    }
}

class WithPrivConst {
    fun magic(): Int = MAGIC

    companion object {
        private const val MAGIC = 0x8b1f
        fun pick(rng: Random = Random): Int = rng.nextInt(10)
    }
}

open class Base(val tag: String)
class MultiLineSub(x: String) : Base(
    x
)

open class FilterBase(val check: (String) -> Boolean)
fun makeFilter(tag: String, check: (String) -> Boolean): FilterBase =
    object : FilterBase(check) {
        fun show(): String = tag
    }

interface Item<A, B>
class Holder(val items: List<Item<String, Int>>)
fun useHolder(f: (List<Item<String, Int>>) -> Holder): Int = f(emptyList()).items.size

fun formatInt(f: (Int) -> String, n: Int): String = f(n)
fun formatBool(f: (Boolean) -> String, b: Boolean): String = f(b)

fun main() {
    println(Proto.VERSION)
    println(Proto.LABEL)
    println(WithPrivConst().magic())
    println(MultiLineSub("m").tag)
    println(makeFilter("t") { it.isNotEmpty() }.check("a"))
    println(useHolder(::Holder))
    println(formatInt(Int::toString, 7))
    println(formatBool(Boolean::toString, true))
}

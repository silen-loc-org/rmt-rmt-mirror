// Value classes as vararg elements, spread operators and generic vararg helpers.
@JvmInline
value class Flag(val bit: Int)

@JvmInline
value class Name(val text: String)

fun combine(vararg flags: Any): Int = flags.fold(0) { acc, f -> acc or (1 shl (f as Flag).bit) }

fun <T> listOfAll(vararg items: T): List<T> = items.toList()

fun <T : Any> firstNonNullArg(vararg items: T?): T? = items.firstOrNull { it != null }

fun <T : Any> joinNames(sep: String, vararg names: T): String = names.joinToString(sep) { it.toString() }

fun countArgs(vararg values: Any?): Int = values.size

fun <T> reverseArgs(vararg xs: T): List<T> = xs.reversed()

fun main() {
    println(combine())
    println(combine(Flag(0)))
    println(combine(Flag(1), Flag(3)))
    val preset = arrayOf(Flag(2), Flag(4))
    println(combine(*preset, Flag(0)))
    println(preset.toList())
    println(listOfAll(Name("a"), Name("b")))
    println(listOfAll<Flag>())
    println(listOfAll(1L, 2L).sum())
    println(listOfAll('x'))
    println(listOfAll(Flag(9), null))
    println(firstNonNullArg<Name>(null, Name("second"), Name("third")))
    println(firstNonNullArg<Int>(null, null))
    println(firstNonNullArg(0, 5))
    println(joinNames("-", Name("x"), Name("y")))
    println(joinNames<Name>(", "))
    val names = arrayOf(Name("p"), Name("q"), Name("r"))
    println(joinNames("|", *names))
    println(joinNames("|", *names.sliceArray(1..2)))
    println(countArgs())
    println(countArgs(null, Flag(1), "s", 3L))
    println(countArgs(*arrayOf<Any?>(null, null)))
    println(reverseArgs(Name("1"), Name("2")))
    println(reverseArgs(1, 2, 3).joinToString())
    println(reverseArgs('a', 'b').size)
    val flagSet = listOfAll(Flag(5), Flag(6)).map { it.bit * 10 }
    println(flagSet)
    println(listOfAll(*names).map { it.text.uppercase() })
    println(listOfAll(*arrayOf<Name?>(null)))
    val mixed = listOfAll<Any>(Flag(1), Name("n"), 2.0)
    println(mixed)
    println(mixed.filterIsInstance<Name>())
    println(combine(*Array(3) { Flag(it) }))
    val boxed: Array<Flag> = arrayOf(Flag(7))
    println(combine(*boxed))
    println(listOfAll(*intArrayOf(4, 5).toTypedArray()))
    println(listOfAll(*doubleArrayOf(0.5).toTypedArray()))
}

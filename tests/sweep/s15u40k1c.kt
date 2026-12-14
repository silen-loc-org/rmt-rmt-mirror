@JvmInline
value class Handle(val id: Long)

@JvmInline
value class Name(val text: String)

fun find(c: Char): Handle? = if (c.isDigit()) Handle(c.digitToInt().toLong()) else null

fun name(c: Char): Name? = if (c.isLetter()) Name(c.toString()) else null

fun main() {
    println(find('1')?.id)
    println(find('x')?.id)
    val x = find('2')?.id
    println(x)
    println(name('q')?.text)
    println(name('7')?.text)
}

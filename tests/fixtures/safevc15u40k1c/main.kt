@JvmInline
value class Handle(val id: Long)

fun find(c: Char): Handle? = if (c.isDigit()) Handle(1L) else null

fun main() {
    println(find('1')?.id)
    val x = find('2')?.id
    println(x)
}

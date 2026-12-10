// A value class over an Int: members with a value class result, boxing into Any and equals.
@JvmInline
value class Flags(val bits: Int) {
    fun has(mask: Int): Boolean = bits and mask == mask
    fun with(mask: Int): Flags = Flags(bits or mask)
}

fun main() {
    val f = Flags(0).with(4).with(1)
    println(f.bits)
    println(f.has(4))
    val boxed: Any = f
    println(boxed)
    println(boxed.hashCode())
    println(boxed == Flags(5))
    println(boxed.equals(Flags(4)))
    println(f.with(8).has(8))
}

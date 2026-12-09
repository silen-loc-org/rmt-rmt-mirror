// Primitive overrides of generic members, with chained returns of the generic type: `Acc<Int>`, `Acc<Double>`.
interface Acc<T> {
    fun add(x: T): Acc<T>
    fun value(): T
}

class IntAcc(private var total: Int = 0) : Acc<Int> {
    override fun add(x: Int): Acc<Int> {
        total += x
        return this
    }
    override fun value(): Int = total
}

class DoubleAcc : Acc<Double> {
    private var t = 0.0
    override fun add(x: Double): Acc<Double> {
        t += x
        return this
    }
    override fun value(): Double = t
}

open class Base<T> {
    open fun pick(a: T, b: T): T = a
}

class Chooser : Base<Long>() {
    override fun pick(a: Long, b: Long): Long = if (a > b) a else b
}

fun <T> fold3(acc: Acc<T>, xs: List<T>): T {
    for (x in xs) acc.add(x)
    return acc.value()
}

fun main() {
    val a: Acc<Int> = IntAcc()
    a.add(3).add(4)
    println(a.value())
    println(fold3(IntAcc(), listOf(1, 2, 3)))
    println(fold3(DoubleAcc(), listOf(0.5, 0.25)))
    val b: Base<Long> = Chooser()
    println(b.pick(3L, 9L))
    println(Chooser().pick(10L, 2L))
    val gen: Acc<Int> = IntAcc(100)
    println(gen.add(1).value())
    val chained = DoubleAcc().add(1.5).add(2.0).value() * 2
    println(chained)
}

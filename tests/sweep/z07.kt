// Generic classes instantiated with primitive type arguments: Box<Int>, Box<Long>, Box<Double>, nested.
class Box<T>(var value: T) {
    fun map(f: (T) -> T): Box<T> = Box(f(value))
    fun get(): T = value
}

class Pair2<A, B>(val first: A, val second: B) {
    override fun toString(): String = "($first, $second)"
}

fun <T> Box<T>.swapWith(other: T): T {
    val old = value
    value = other
    return old
}

fun main() {
    val bi = Box(5)
    val bl = Box(10L)
    val bd = Box(2.5)
    println(bi.get() + 1)
    println(bl.get() * 3)
    println(bd.get() / 2)
    val doubled = bi.map { it * 2 }
    println(doubled.value)
    println(bl.map { it + 1L }.get())
    println(bi.swapWith(99))
    println(bi.value)
    val pair = Pair2(3, 'c')
    println(pair)
    println(pair.first + 4)
    println(pair.second.code)
    val nested = Box(Box(1))
    nested.value.value += 41
    println(nested.get().get())
    val bb = Box(true)
    println(!bb.get())
    val arr = Box(intArrayOf(1, 2))
    arr.value[0] += 9
    println(arr.get().sum())
}

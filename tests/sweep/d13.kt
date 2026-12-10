// Boxing of Int, Long, Double, Char and Boolean through type parameters and generic containers.
class Slot2<T>(var value: T) {
    fun swap(next: T): T {
        val old = value
        value = next
        return old
    }
}

fun <T> identity(x: T): T = x

fun <T> twice(x: T): Pair<T, T> = Pair(x, x)

fun <T> describe(x: T): String = "value=$x type=${typeName(x)}"

fun typeName(x: Any?): String = when (x) {
    is Int -> "Int"
    is Long -> "Long"
    is Double -> "Double"
    is Char -> "Char"
    is Boolean -> "Boolean"
    null -> "null"
    else -> "other"
}

fun <T> sumWith(xs: List<T>, add: (T, T) -> T, zero: T): T = xs.fold(zero, add)

fun <T : Comparable<T>> bestOf(xs: List<T>): T = xs.reduce { a, b -> if (b > a) b else a }

fun main() {
    val i = Slot2(10)
    println(i.swap(11))
    println(i.value + 1)
    val l = Slot2(1L shl 33)
    println(l.swap(-2L))
    println(l.value)
    val d = Slot2(0.1)
    println(d.swap(2.5))
    println(d.value * 4)
    val c = Slot2('k')
    println(c.swap('m'))
    println(c.value.code)
    val b = Slot2(true)
    println(b.swap(false))
    println(!b.value)

    println(identity(42))
    println(identity(42L))
    println(identity(4.0f))
    println(identity('z'))
    println(identity(false))
    println(twice(3))
    println(twice('q'))
    println(twice(2.0))
    println(describe(7))
    println(describe(7L))
    println(describe(7.0))
    println(describe('7'))
    println(describe(false))
    println(describe(null as Int?))

    val ints: List<Int> = listOf(1, 2, 3)
    println(sumWith(ints, { a, b -> a + b }, 0))
    val longs = listOf(10L, 20L)
    println(sumWith(longs, { a, b -> a * b }, 1L))
    val doubles = listOf(0.5, 0.25)
    println(sumWith(doubles, { a, b -> a - b }, 1.0))
    println(sumWith(listOf('a', 'b'), { a, b -> if (a > b) a else b }, 'A'))
    println(sumWith(listOf(true, false), { a, b -> a xor b }, false))
    println(bestOf(listOf(3, 9, 4)))
    println(bestOf(listOf(3L, -9L)))
    println(bestOf(listOf('x', 'b')))
    println(bestOf(listOf(0.5, 0.75)))

    val mixedBoxes: List<Any> = listOf(1, 2L, 3.0, 'c', true)
    println(mixedBoxes)
    println(mixedBoxes.map { describe(it) })
    val intMap = mapOf(1 to 'a', 2 to 'b')
    println(intMap.values.map { it.code + 1 })
    println(intMap[2]?.uppercaseChar())
    val boolMap = mapOf('t' to true, 'f' to false)
    println(boolMap)
    println(boolMap.filterValues { it }.keys)
    val longToDouble = listOf(1L, 2L).associateWith { it.toDouble() / 4 }
    println(longToDouble)
    println(listOf(1.5, 2.5).sum() + listOf(2L).sum())
}

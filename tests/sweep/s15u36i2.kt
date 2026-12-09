// Stores on an erased receiver (row 15u36i2): the receiver read as `T` is cast to its class before the setter, a
// primitive stored into `T` is boxed, and a compound on it stores the receiver in a temporary.
class Box<T>(var value: T)

class Holder2(var inner: Box<Box<Int>>)

fun main() {
    val nested = Box(Box(1))
    nested.value.value = 5
    nested.value.value += 41
    println(nested.value.value)
    val b = Box(1)
    b.value = 5
    b.value -= 2
    println(b.value)
    val s = Box(Box("a"))
    s.value.value = "b"
    println(s.value.value)
    val h = Holder2(Box(Box(7)))
    h.inner.value.value = 8
    h.inner.value.value *= 3
    println(h.inner.value.value)
    val d = Box(Box(2.5))
    d.value.value = 1.5
    println(d.value.value)
}

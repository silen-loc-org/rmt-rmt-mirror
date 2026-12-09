// Stores on an erased receiver (row 15u36i2): `nested.value` is read as `T`, so the setter's receiver is cast to
// its class first, and a primitive stored into the erased `T` is boxed. A compound needs the receiver in a temporary.
class Box<T>(var value: T)

fun main() {
    val nested = Box(Box(1))
    nested.value.value = 5
    nested.value.value += 41
    println(nested.value.value)
    val b = Box(1)
    b.value = 5
    b.value += 41
    println(b.value)
    val s = Box(Box("a"))
    s.value.value = "b"
    println(s.value.value)
}

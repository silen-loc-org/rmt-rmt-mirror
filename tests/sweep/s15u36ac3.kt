// Row 15u36ac3: primitive `IntArray.getOrElse` initializers, lambda `nop` kept before the store.
fun main() {
    val acc = IntArray(3)
    acc[1] = 5
    val a = acc.getOrElse(0) { 1 }
    val b = acc.getOrElse(1) { 2 }
    val c = acc.getOrElse(7) { 3 }
    val d = acc.getOrElse(2 - 1) { i -> i * 10 }
    println(a + b + c + d)
    println(c)
}

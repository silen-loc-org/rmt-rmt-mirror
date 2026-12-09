class Box<T>(val v: T) { fun get(): T = v }
fun main() { val b = Box(42); println(b.get() + 1); val s = Box("s"); println(s.get().length) }

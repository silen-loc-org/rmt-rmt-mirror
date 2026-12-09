class Outer(val a: Int) { inner class In { fun get() = a + 1 }; class Nest { fun get() = 9 } }
fun main() { println(Outer(4).In().get()); println(Outer.Nest().get()) }

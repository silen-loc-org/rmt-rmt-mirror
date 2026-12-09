interface Cb { fun on(x: Int): Int }
fun main() { val cb = object : Cb { override fun on(x: Int) = x * 7 }; println(cb.on(3)) }

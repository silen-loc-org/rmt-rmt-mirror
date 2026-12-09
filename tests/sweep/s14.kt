class C(var n: Int) { fun bump() { n += 1 } }
fun main() { val c = C(1); c.bump(); c.n = c.n * 5; println(c.n) }

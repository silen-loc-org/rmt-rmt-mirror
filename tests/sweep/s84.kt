class L { lateinit var s: String; fun ok() = ::s.isInitialized }
fun main() { val l = L(); println(l.ok()); l.s = "x"; println(l.ok()); println(l.s) }

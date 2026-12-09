class O { var n = 0; set(v) { field = v + 1 }; fun inc() { n++ } }
class G { var n = 0; get() = field + 1; fun inc() { n++ } }
fun main() { val o = O(); o.inc(); println(o.n); val g = G(); g.inc(); println(g.n) }

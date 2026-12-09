interface Named { val name: String }
class D(n: Named) : Named by n
fun main() { val d = D(object : Named { override val name = "del" }); println(d.name) }

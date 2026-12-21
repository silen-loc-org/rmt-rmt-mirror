// A discarded constant or local read that ends an inline `Unit` lambda body is a `nop` (kotlinc's pop-backward propagation).
fun main() {
    val h: String? = "x".also { null }
    val k: String = "x".also { 5 }
    val m: String = "x".also { "s" }
    val n: String = "x".also { k }
    println(h)
    println(k)
    println(m)
    println(n)
}

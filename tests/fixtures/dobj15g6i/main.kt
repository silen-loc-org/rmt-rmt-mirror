package a.b
private data object Cs
object Outer {
    data object In
}
fun main() {
    println(Cs)
    println(Cs.hashCode())
    println(Outer.In)
}

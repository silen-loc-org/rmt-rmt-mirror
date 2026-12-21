fun n(i: Int) {
    println(i as? Number)
    println(i as? Any)
    println(i as? Comparable<Int>)
    println(i as? Any?)
    println(i as? Number?)
}
fun c(x: Char) { println(x as? Number) }
fun main() {
    n(3)
    c('c')
}

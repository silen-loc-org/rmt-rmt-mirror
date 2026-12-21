class G<T>(val t: T) {
    constructor(i: Int) : this(0 as T) {
        println(i as T)
    }
}
fun main() { println(G<Int>(3).t) }

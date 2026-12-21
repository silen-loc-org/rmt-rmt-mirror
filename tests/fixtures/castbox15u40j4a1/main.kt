class G<T>(val t: T) {
    fun p(i: Int) {
        println(i as T)
        println(i as T)
    }
}
fun main() { G<Int>(0).p(3) }

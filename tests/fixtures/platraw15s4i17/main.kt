fun main() {
    val m = java.util.TreeMap<Int, String>()
    m[1] = "a"
    m[3] = "b"
    println(m.firstKey() to m.lastKey())
}

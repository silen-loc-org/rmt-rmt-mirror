// A `private var` of an anonymous object sets `IS_VAR` and `HAS_SETTER` in its property flags (no setter method).
fun main() {
    val o = object {
        private var cur = 3
        fun next(): Int {
            cur++
            return cur
        }
    }
    println(o.next())
    println(o.next())
}

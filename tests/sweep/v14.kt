import java.util.TreeMap
fun main() { val t = TreeMap<String, Int>(); t["b"] = 2; t["a"] = 1; println(t.firstKey()); println(t); println(t.headMap("b")) }

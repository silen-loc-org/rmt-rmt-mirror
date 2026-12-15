import java.util.ArrayDeque
import java.util.HashMap
import java.util.TreeMap

fun fD(q: ArrayDeque<Int>) = q.poll()
fun fP(q: ArrayDeque<Int>) = q.peek()
fun fPop(q: ArrayDeque<Int>) = q.pop()
fun fHG(m: HashMap<String, Int>) = m.get("a")
fun fTF(t: TreeMap<String, Int>) = t.firstKey()

fun main() {
    val q = ArrayDeque<Int>()
    q.add(3)
    println(fD(q))
    println(fP(q))
    println(fPop(q))
    val m = HashMap<String, Int>()
    m.put("a", 5)
    println(fHG(m))
    val t = TreeMap<String, Int>()
    t.put("k", 1)
    println(fTF(t))
}

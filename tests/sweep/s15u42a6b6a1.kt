import java.util.ArrayDeque
import java.util.ArrayList
import java.util.HashMap
import java.util.TreeMap

fun fD(q: ArrayDeque<Int>) = q.poll()
fun fP(q: ArrayDeque<Int>) = q.peek()
fun fPop(q: ArrayDeque<Int>) = q.pop()
fun fHG(m: HashMap<String, Int>) = m.get("a")
fun fTF(t: TreeMap<String, Int>) = t.firstKey()
fun fAG(l: ArrayList<Int>) = l.get(0)
fun fNul(q: ArrayDeque<String>) = q.poll()

fun main() {
    val q = ArrayDeque<Int>()
    q.add(3)
    q.add(4)
    println(fD(q))
    println(fP(q))
    println(fPop(q))
    println(fD(q))
    println(fD(q) == null)
    val m = HashMap<String, Int>()
    m.put("a", 5)
    println(fHG(m))
    println(fHG(HashMap<String, Int>()) == null)
    val t = TreeMap<String, Int>()
    t.put("k", 1)
    println(fTF(t))
    val l = ArrayList<Int>()
    l.add(7)
    println(fAG(l))
    val s = ArrayDeque<String>()
    s.add("x")
    println(fNul(s))
    println(fNul(ArrayDeque<String>()) == null)
}

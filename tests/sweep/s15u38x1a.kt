// Star projections of Java classes that Kotlin names with a typealias (`HashMap`, `LinkedHashMap`, `ArrayList`, `TreeMap`,
// `HashSet`): the alias's star argument stays a star projection, so the `Signature` writes `**` and `*` (row 15u38x1a).
// Interfaces and `kotlin.Pair` with stars are unchanged.
fun size(m: HashMap<*, *>): Int = m.size
fun hashStar(h: HashMap<String, *>): Int = h.size
fun linkedStar(h: LinkedHashMap<*, String>): Int = h.size
fun retHash(): HashMap<*, *> = HashMap<String, Int>()
fun alArr(l: ArrayList<*>): Int = l.size
fun alFq(l: java.util.ArrayList<*>): Int = l.size
fun treeStar(m: java.util.TreeMap<*, *>): Int = m.size
fun hashSet(s: HashSet<*>): Int = s.size
fun mapStar(m: Map<*, *>): Int = m.size
fun listStar(l: List<*>): Int = l.size
fun cmpStar(c: Comparable<*>): Int = c.hashCode()
fun arrStar(a: Array<*>): Int = a.size
fun mutStar(m: MutableMap<String, *>): Int = m.size
fun retMap(): Map<*, *> = mapOf<String, Int>()
fun retList(): List<*> = listOf(1)
fun retArr(): Array<*> = arrayOfNulls<Any>(2)
fun retMutStar(): MutableMap<String, *> = HashMap<String, Int>()
fun pairStar(p: Pair<*, *>): Any? = p.first
fun hashMapOut(m: HashMap<out Any, *>): Int = m.size
fun mapEntry(e: Map.Entry<*, *>): Any? = e.key

fun main() {
    println(size(HashMap<String, Int>()))
    println(hashStar(HashMap<String, Int>()))
    println(linkedStar(LinkedHashMap<Int, String>()))
    println(retHash())
    println(alArr(ArrayList<Int>()))
    println(alFq(ArrayList<Int>()))
    println(treeStar(java.util.TreeMap<String, Int>()))
    println(hashSet(HashSet<Int>()))
    println(mapStar(mapOf(1 to 2)))
    println(listStar(listOf(1)))
    println(cmpStar("a"))
    println(arrStar(arrayOf(1)))
    println(mutStar(HashMap<String, Int>()))
    println(retMap())
    println(retList())
    println(retCmp())
    println(retArr().size)
    println(retMutStar())
    println(pairStar(Pair(1, "x")))
    println(hashMapOut(HashMap<String, Int>()))
    println(mapEntry(mapOf(1 to 2).entries.first()))
}

fun retCmp(): Comparable<*> = "a"

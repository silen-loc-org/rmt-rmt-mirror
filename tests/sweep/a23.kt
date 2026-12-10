// Pairs, triples, destructuring in lambdas, unzip, associateWith, and generic helpers with inferred types.
data class Point3(val x: Int, val y: Int, val z: Int)

fun <A, B, C> zip3(a: List<A>, b: List<B>, c: List<C>): List<Triple<A, B, C>> {
    val n = minOf(a.size, b.size, c.size)
    return (0 until n).map { Triple(a[it], b[it], c[it]) }
}

fun minMax(xs: List<Int>): Pair<Int, Int>? {
    if (xs.isEmpty()) return null
    var lo = xs[0]
    var hi = xs[0]
    for (x in xs) {
        if (x < lo) lo = x
        if (x > hi) hi = x
    }
    return lo to hi
}

fun swapPair(p: Pair<String, Int>): Pair<Int, String> = p.second to p.first

fun main() {
    val names = listOf("ada", "bob", "cy")
    val ages = listOf(36, 41, 19)
    val cities = listOf("oslo", "rome", "lima", "kyiv")
    println(zip3(names, ages, cities))
    val (n1, a1, c1) = zip3(names, ages, cities)[1]
    println("$n1 $a1 $c1")
    val (lo, hi) = minMax(ages)!!
    println("$lo..$hi")
    println(minMax(emptyList()))
    val pairs = names.zip(ages)
    val (nameList, ageList) = pairs.unzip()
    println(nameList)
    println(ageList.sum())
    val lookup = names.associateWith { it.length * 10 }
    println(lookup)
    val byAge = ages.zip(names).associate { (age, name) -> name to age }
    println(byAge.filter { (_, v) -> v > 30 }.keys)
    println(swapPair("k" to 7))
    val p = Point3(1, 2, 3)
    val (x, _, z) = p
    println(x + z)
    val list3 = listOf(Point3(0, 0, 1), Point3(2, 2, 2), Point3(-1, 4, 0))
    val mapped = list3.map { (x1, y1, z1) -> x1 * y1 + z1 }
    println(mapped)
    val sortedBy = list3.sortedBy { it.x }.map { it.copy(z = it.z + 100) }
    println(sortedBy.last())
    val indexed = cities.mapIndexed { i, s -> "$i:$s" }
    println(indexed)
    val pairsWithIdx = cities.withIndex().associate { (i, s) -> s to i }
    println(pairsWithIdx["lima"])
    val ext = pairs.map { (n, a) -> Triple(n.first(), a % 10, n.length) }
    println(ext)
    println(pairs.sumOf { it.second })
    val maxBy = pairs.maxByOrNull { it.second }?.first
    println(maxBy)
}

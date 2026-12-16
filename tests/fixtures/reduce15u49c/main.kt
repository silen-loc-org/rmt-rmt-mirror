fun main() {
    val m = mapOf("a" to setOf(1, 2), "b" to setOf(2, 3), "c" to setOf(3, 4))
    val common = m.values.reduce { acc, s -> acc intersect s }
    println("common=$common")
    val l = listOf(setOf(1, 2), setOf(2))
    val c2 = l.reduce { acc, s -> acc intersect s }
    println("c2=$c2")
    val s3: Set<Int> = l.reduce { acc, s -> acc union s }
    println("s3=$s3")
}

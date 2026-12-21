interface Repository<T, K> {
    fun save(item: T): T
    fun findById(id: K): T?
    fun <R> mapAll(transform: (T) -> R): List<R>
}

data class Employee(val id: Int, val name: String, val dept: String, val salary: Int) : Comparable<Employee> {
    override fun compareTo(other: Employee): Int =
        compareValuesBy(this, other, { it.dept }, { -it.salary }, { it.name })
}

class MemRepo : Repository<Employee, Int> {
    private val store = LinkedHashMap<Int, Employee>()

    override fun save(item: Employee): Employee {
        store[item.id] = item
        return item
    }

    override fun findById(id: Int): Employee? = store[id]

    override fun <R> mapAll(transform: (Employee) -> R): List<R> = store.values.map(transform)
}

fun <T : Comparable<T>> List<T>.secondLargest(): T? = sorted().getOrNull(size - 2)

fun <T> Repository<T, *>.saveAll(items: List<T>): Int {
    var count = 0
    for (item in items) {
        save(item)
        count++
    }
    return count
}

class Version(val major: Int, val minor: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = compareBy<Version>({ it.major }, { it.minor }).compare(this, other)
    override fun toString(): String = "v$major.$minor"
}

fun main() {
    val repo = MemRepo()
    val staff = listOf(
        Employee(1, "Ines", "ops", 5200),
        Employee(2, "Tomas", "dev", 6100),
        Employee(3, "Ada", "dev", 7300),
        Employee(4, "Lee", "sales", 4800),
        Employee(5, "Bea", "ops", 5200)
    )
    println("saved ${repo.saveAll(staff)}")
    println(repo.findById(3)?.name ?: "missing")
    println(repo.findById(9)?.name ?: "missing")

    println(repo.mapAll { it.salary }.sum())
    println(repo.mapAll { "${it.id}:${it.name}" })

    val sorted = staff.sorted()
    println(sorted.map { it.name })

    val byDeptThenName = staff.sortedWith(compareBy<Employee> { it.dept }.thenBy { it.name })
    println(byDeptThenName.map { it.name })

    val bySalaryDesc = staff.sortedWith(compareByDescending<Employee> { it.salary }.thenBy { it.id })
    println(bySalaryDesc.map { "${it.name}=${it.salary}" })

    println(staff.maxWith(compareBy { it.salary }).name)
    println(staff.minWith(compareBy<Employee> { it.dept.length }.thenByDescending { it.id }).name)
    println(listOf(3, 9, 4).secondLargest())
    println(listOf("solo").secondLargest())

    val versions = listOf(Version(1, 10), Version(1, 2), Version(0, 9))
    println(versions.sorted())
    println(versions.max())
}

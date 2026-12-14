export type MetricsDays = 7 | 30 | 90;

export type DashboardMetrics = {
    days: MetricsDays;
    received: number;
    new: number;
    inProgress: number;
    resolved: number;
    activity: { day: string; count: number }[];
};
